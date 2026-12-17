//! The shared world over the local transport under a bad network (HM-29):
//! every client ends on exactly the host's world, whatever the network did.

use std::time::{Duration, Instant};

use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::world::flags;
use hlamp_net::{
    Action, Client, ClientEvent, Conditions, EntState, Host, HostEvent, Listed, Moving, QTransform,
    Spawn, World,
};

const ADDON: &str = "0.7.0";

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn list(n: u32, map: &str) -> Vec<Listed> {
    (1..=n)
        .map(|id| Listed {
            id,
            class: if id % 3 == 0 {
                "prop_door_rotating"
            } else {
                "prop_physics"
            }
            .into(),
            name: format!("{map}_{}", id % 7),
            pos: [id as i32 * 32, -(id as i32), 0],
        })
        .collect()
}

struct Sim {
    host: Host<LocalHost>,
    host_events: Vec<HostEvent>,
    clients: Vec<Client<LocalClient>>,
    net: Conditions,
}

impl Sim {
    fn new(net: Conditions) -> Sim {
        let t = LocalHost::bind_with("127.0.0.1:0", net.for_end(0)).unwrap();
        Sim {
            host: Host::new(t, "host", ADDON, "a2_quarantine_entrance"),
            host_events: Vec::new(),
            clients: Vec::new(),
            net,
        }
    }

    fn join(&mut self) {
        let k = self.clients.len() as u64 + 1;
        let t = LocalClient::connect_with(self.host.transport().local_addr(), self.net.for_end(k))
            .unwrap();
        self.clients.push(Client::new(t, &format!("c{k}"), ADDON));
    }

    fn pump(&mut self) {
        let ev = self.host.pump(Duration::from_millis(1));
        self.host_events.extend(ev);
        for c in &mut self.clients {
            c.pump(Duration::ZERO);
        }
    }

    /// One scripted round: about 1 ms of wall time, spent pumping without
    /// a timed wait. A 1 ms timed wait lasts a whole timer tick on Windows
    /// (about 15 ms), which made 600 rounds take 9 s instead of 0.6 s
    /// (HM-223); the shaped network's delays still span many rounds.
    fn round(&mut self) {
        let end = Instant::now() + Duration::from_millis(1);
        loop {
            let ev = self.host.pump(Duration::ZERO);
            self.host_events.extend(ev);
            for c in &mut self.clients {
                c.pump(Duration::ZERO);
            }
            if Instant::now() >= end {
                break;
            }
            std::thread::yield_now();
        }
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&Sim) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "timed out waiting for: {what}");
            self.pump();
        }
    }

    /// Every client has the host's world: map generation, list, every
    /// entity's version and state, the checkpoint.
    fn converged(&self) -> bool {
        let h = self.host.world();
        self.clients.iter().all(|c| {
            let w = c.world();
            c.slot().is_some()
                && w.gen() == h.gen()
                && w.map() == h.map()
                && w.list() == h.list()
                && w.entries() == h.entries()
                && w.checkpoint() == h.checkpoint()
        })
    }

    fn describe(&self) -> String {
        let h = self.host.world();
        self.clients
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let w = c.world();
                format!(
                    "client {i}: gen {} (host {}), {} listed (host {}), {} states (host {})",
                    w.gen(),
                    h.gen(),
                    w.list().len(),
                    h.list().len(),
                    w.entries().len(),
                    h.entries().len()
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn random_state(rng: &mut Rng) -> EntState {
    let bits = [
        flags::OPEN,
        flags::LOCKED,
        flags::FIRED,
        flags::BROKEN,
        flags::ON,
        flags::REMOVED,
    ];
    let mut s = EntState::default();
    for b in bits {
        if rng.below(3) == 0 {
            s.flags |= b;
        }
    }
    if rng.below(2) == 0 {
        s.health = Some(rng.below(100) as i32);
    }
    if rng.below(4) == 0 {
        s.owner = rng.below(4) as u8;
    }
    if rng.below(4) == 0 {
        s.rest = Some(QTransform {
            pos: [rng.below(1000) as i32, 0, 0],
            ang: [0, (rng.below(36000) as i32 - 17999) as i16, 0],
        });
    }
    if rng.below(3) == 0 {
        s.epoch = rng.below(3) as u16;
    }
    s
}

/// The host changes a lot of states, sends motion, moves to a new map
/// midway (a new generation with new ids) and takes a late joiner, all over
/// a bad network; every client ends on the host's world exactly.
fn converges_under(net: Conditions, seed: u64) {
    let mut sim = Sim::new(net);
    let mut rng = Rng(seed | 1);
    sim.host.set_list(list(300, "a"));
    sim.join();
    sim.join();
    sim.until("two clients welcomed", |s| {
        s.clients.iter().all(|c| c.slot().is_some())
    });

    for round in 0..600 {
        let id = 1 + rng.below(300) as u32;
        sim.host.set_state(id, random_state(&mut rng));
        if round % 10 == 0 {
            let moving: Vec<Moving> = (0..60)
                .map(|k| Moving {
                    id: 1 + k,
                    epoch: sim.host.world().state_of(1 + k).epoch,
                    at: QTransform {
                        pos: [round, k as i32, 0],
                        ang: [0; 3],
                    },
                    vel: [0; 3],
                    anim: (k % 7) as u16,
                })
                .collect();
            sim.host.send_motion(&moving);
        }
        if round == 200 {
            sim.host
                .set_checkpoint("save_top_of_train", QTransform::default());
        }
        if round == 300 {
            // A level change: new map generation, new list.
            sim.host.new_map("a2_pistol");
            sim.host.set_list(list(250, "b"));
        }
        if round == 400 {
            sim.join(); // joins in the middle of it all
        }
        sim.round();
    }
    sim.until("every client on the host's world", |s| s.converged());
    if !net.is_none() {
        // The network really was bad: what the clients received was lost
        // and reordered on the way.
        let mut lost = 0;
        let mut reordered = 0;
        for c in &mut sim.clients {
            let st = c.transport().net_stats().expect("shaped");
            lost += st.lost;
            reordered += st.reordered;
        }
        assert!(
            lost > 0 && reordered > 0,
            "lost {lost}, reordered {reordered}"
        );
    }
    assert!(!sim.host.world().entries().is_empty());
    assert_eq!(sim.host.world().map(), "a2_pistol");
    for c in &sim.clients {
        // Motion from the first map never lands in the second.
        assert!(c.world().motion().keys().all(|id| *id <= 250));
    }
}

#[test]
fn clients_converge_on_a_good_network() {
    converges_under(Conditions::none(), 7);
}

#[test]
fn clients_converge_on_a_bad_network() {
    converges_under(Conditions::bad(29), 29);
    converges_under(Conditions::bad(4), 4);
}

/// A client asks for a removal; the host applies it once, and every client
/// (the asker too) learns the result from the host, once.
#[test]
fn a_request_comes_back_as_the_host_s_result() {
    let mut sim = Sim::new(Conditions::bad(3));
    sim.host.set_list(list(10, "a"));
    sim.join();
    sim.join();
    sim.until("listed", |s| {
        s.clients
            .iter()
            .all(|c| c.slot().is_some() && c.world().is_listed())
    });
    // The host hands out slots in the order the hellos arrive, and on the bad
    // network the second client's can arrive first (HM-247).
    let asker = sim.clients[0].slot().unwrap();
    sim.clients[0].request(4, Action::Remove);
    sim.until("the request", |s| {
        s.host_events
            .iter()
            .any(|e| matches!(e, HostEvent::Request { id: 4, .. }))
    });
    let reqs: Vec<HostEvent> = sim
        .host_events
        .iter()
        .filter(|e| matches!(e, HostEvent::Request { .. }))
        .cloned()
        .collect();
    assert_eq!(
        reqs,
        vec![HostEvent::Request {
            slot: asker,
            id: 4,
            ver: 0,
            action: Action::Remove
        }]
    );
    // The host's app applies it; its game reports the removal (twice, as a
    // game might): one version, one message.
    let removed = EntState {
        flags: flags::REMOVED,
        ..EntState::default()
    };
    assert_eq!(sim.host.set_state(4, removed.clone()), Some(1));
    assert_eq!(sim.host.set_state(4, removed.clone()), None);
    sim.until("converged", |s| s.converged());
    for c in &mut sim.clients {
        let states = c.pump(Duration::from_millis(50));
        assert!(states.is_empty(), "nothing more comes: {states:?}");
        assert_eq!(c.world().get(4).unwrap().state, removed);
    }
}

/// A request made for the old map generation, arriving after the host moved
/// on, is dropped: an id of the old map never reaches the new map's entity.
#[test]
fn a_request_from_another_generation_is_dropped() {
    let mut sim = Sim::new(Conditions::none());
    sim.host.set_list(list(10, "a"));
    sim.join();
    sim.until("listed", |s| s.clients[0].world().is_listed());
    // The host moves on before the client hears of it.
    sim.host.new_map("a2_pistol");
    sim.clients[0].request(4, Action::Remove);
    sim.until("the client moved too", |s| {
        s.clients[0].world().map() == "a2_pistol"
    });
    let end = Instant::now() + Duration::from_millis(200);
    while Instant::now() < end {
        sim.pump();
    }
    assert!(!sim
        .host_events
        .iter()
        .any(|e| matches!(e, HostEvent::Request { .. })));
    assert_eq!(sim.host.stale_requests(), 1);
}

/// The client's events: each state change once, in version order per
/// entity, even when the network duplicates and the host repeats.
#[test]
fn each_change_reaches_a_client_once() {
    let mut sim = Sim::new(Conditions::bad(11));
    sim.host.set_list(list(5, "a"));
    sim.join();
    sim.until("listed", |s| s.clients[0].world().is_listed());
    let mut seen = Vec::new();
    for hp in (0..50).rev() {
        sim.host.set_state(
            2,
            EntState {
                health: Some(hp),
                ..EntState::default()
            },
        );
        sim.host.set_state(
            2,
            EntState {
                health: Some(hp),
                ..EntState::default()
            },
        );
        sim.host.pump(Duration::ZERO);
        for ev in sim.clients[0].pump(Duration::ZERO) {
            if let ClientEvent::State { id: 2, ver, .. } = ev {
                seen.push(ver);
            }
        }
    }
    let end = Instant::now() + Duration::from_secs(10);
    while seen.last() != Some(&50) {
        assert!(Instant::now() < end, "{}", sim.describe());
        sim.host.pump(Duration::from_millis(1));
        for ev in sim.clients[0].pump(Duration::ZERO) {
            if let ClientEvent::State { id: 2, ver, .. } = ev {
                seen.push(ver);
            }
        }
    }
    assert_eq!(seen, (1..=50).collect::<Vec<u32>>());
}

/// A refused request (HM-41): the host sends the asking client alone the
/// entity's state again, and that client puts it back even though the
/// version is not newer.
#[test]
fn a_restate_goes_to_the_asking_client_only() {
    let mut sim = Sim::new(Conditions::bad(41));
    sim.host.set_list(list(10, "a"));
    sim.join();
    sim.join();
    let open = EntState {
        flags: flags::OPEN,
        ..EntState::default()
    };
    sim.host.set_state(3, open.clone());
    sim.until("converged", |s| s.converged());
    let slot = sim.clients[1].slot().unwrap();
    assert!(sim.host.restate(slot, 3));
    assert!(!sim.host.restate(9, 3), "no client has slot 9");
    let mut got: Vec<Vec<ClientEvent>> = vec![Vec::new(), Vec::new()];
    let end = Instant::now() + Duration::from_secs(10);
    while got[1].is_empty() {
        assert!(Instant::now() < end, "the restate never came");
        sim.host.pump(Duration::from_millis(1));
        for (i, c) in sim.clients.iter_mut().enumerate() {
            got[i].extend(
                c.pump(Duration::ZERO)
                    .into_iter()
                    .filter(|e| matches!(e, ClientEvent::Restate { .. })),
            );
        }
    }
    sim.host.pump(Duration::from_millis(200));
    for (i, c) in sim.clients.iter_mut().enumerate() {
        got[i].extend(
            c.pump(Duration::from_millis(50))
                .into_iter()
                .filter(|e| matches!(e, ClientEvent::Restate { .. })),
        );
    }
    assert!(got[0].is_empty(), "{:?}", got[0]);
    assert_eq!(
        got[1],
        vec![ClientEvent::Restate {
            id: 3,
            state: open.clone()
        }]
    );
    // An entity the host never changed is put back to the default state.
    sim.host.restate(slot, 5);
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < end, "the second restate never came");
        sim.host.pump(Duration::from_millis(1));
        let evs = sim.clients[1].pump(Duration::ZERO);
        if evs.contains(&ClientEvent::Restate {
            id: 5,
            state: EntState::default(),
        }) {
            break;
        }
    }
    // HM-40: without making an entry the host doesn't have.
    assert!(sim.clients[1].world().get(5).is_none());
    assert!(sim.converged(), "{}", sim.describe());
}

/// HM-32: a hit by the host's enemy goes to the hurt player's game only,
/// once, even on a bad network; an enemy's animation rides every sample.
#[test]
fn a_hurt_goes_to_that_player_only_and_animation_rides_motion() {
    let mut sim = Sim::new(Conditions::bad(32));
    sim.host.set_list(list(10, "a"));
    sim.join();
    sim.join();
    sim.until("converged", |s| s.converged());
    let slot = sim.clients[1].slot().unwrap();
    assert!(sim.host.hurt(slot, 4, 15));
    assert!(!sim.host.hurt(9, 4, 15), "no client has slot 9");
    let mut got: Vec<Vec<ClientEvent>> = vec![Vec::new(), Vec::new()];
    let mut anims: Vec<u16> = Vec::new();
    let end = Instant::now() + Duration::from_secs(10);
    let mut tick = 0;
    while got[1].is_empty() || anims.is_empty() {
        assert!(Instant::now() < end, "the hurt or the motion never came");
        tick += 1;
        if tick % 20 == 0 {
            sim.host.send_motion(&[Moving {
                id: 4,
                anim: 3,
                ..Moving::default()
            }]);
        }
        sim.host.pump(Duration::from_millis(1));
        for (i, c) in sim.clients.iter_mut().enumerate() {
            for e in c.pump(Duration::ZERO) {
                match e {
                    ClientEvent::Hurt { .. } => got[i].push(e),
                    ClientEvent::Motion { list, .. } if i == 0 => {
                        anims.extend(list.iter().map(|m| m.anim))
                    }
                    _ => {}
                }
            }
        }
    }
    sim.host.pump(Duration::from_millis(300));
    for (i, c) in sim.clients.iter_mut().enumerate() {
        got[i].extend(
            c.pump(Duration::from_millis(50))
                .into_iter()
                .filter(|e| matches!(e, ClientEvent::Hurt { .. })),
        );
    }
    assert!(got[0].is_empty(), "{:?}", got[0]);
    assert_eq!(got[1], vec![ClientEvent::Hurt { id: 4, amount: 15 }]);
    assert!(anims.iter().all(|a| *a == 3), "{anims:?}");
}

/// HM-31: a client's game simulates a prop it owns; the host takes its
/// samples only from the owner under the current epoch, and passes them on
/// to everyone but the owner. A claim against an old epoch loses.
#[test]
fn owner_motion_goes_through_the_host_only_from_the_owner() {
    use hlamp_net::props;
    let mut sim = Sim::new(Conditions::none());
    sim.host.set_list(list(10, "a"));
    sim.join();
    sim.join();
    sim.until("two clients on the list", |s| {
        s.clients
            .iter()
            .all(|c| c.slot().is_some() && c.world().is_listed())
    });
    let (a, b) = (
        sim.clients[0].slot().unwrap(),
        sim.clients[1].slot().unwrap(),
    );
    // Both clients claim prop 1 under epoch 0; the host grants the first.
    sim.clients[0].request(1, Action::Claim(0));
    sim.clients[1].request(1, Action::Claim(0));
    sim.until("both claims", |s| {
        s.host_events
            .iter()
            .filter(|e| matches!(e, HostEvent::Request { .. }))
            .count()
            == 2
    });
    let mut granted = Vec::new();
    for e in std::mem::take(&mut sim.host_events) {
        if let HostEvent::Request {
            slot,
            id,
            action: Action::Claim(epoch),
            ..
        } = e
        {
            if let Ok(s) = props::claim(sim.host.world(), id, slot, epoch) {
                sim.host.set_state(id, s);
                granted.push(slot);
            }
        }
    }
    assert_eq!(granted.len(), 1, "one claim wins");
    let (a, b) = (granted[0], if granted[0] == a { b } else { a });
    // Index of the owner's and the other's client.
    let own = sim
        .clients
        .iter()
        .position(|c| c.slot() == Some(a))
        .unwrap();
    let other = 1 - own;
    sim.until("the grant reaches both", |s| {
        s.clients.iter().all(|c| c.world().state_of(1).owner == a)
    });
    let epoch = sim.host.world().state_of(1).epoch;
    assert_eq!(epoch, 1);
    let at = |x: i32| QTransform {
        pos: [x, 0, 0],
        ang: [0; 3],
    };
    // The loser's samples, and the owner's under the old epoch, are dropped.
    sim.clients[other].send_owner_motion(&[Moving {
        id: 1,
        epoch,
        at: at(5),
        vel: [0; 3],
        anim: 0,
    }]);
    sim.clients[own].send_owner_motion(&[Moving {
        id: 1,
        epoch: 0,
        at: at(6),
        vel: [0; 3],
        anim: 0,
    }]);
    sim.clients[own].send_owner_motion(&[Moving {
        id: 1,
        epoch,
        at: at(7),
        vel: [100, 0, 0],
        anim: 0,
    }]);
    let mut seen: Vec<(usize, Moving)> = Vec::new();
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && !seen.iter().any(|(k, _)| *k == other) {
        let ev = sim.host.pump(Duration::from_millis(1));
        sim.host_events.extend(ev);
        for (k, c) in sim.clients.iter_mut().enumerate() {
            for e in c.pump(Duration::ZERO) {
                if let ClientEvent::Motion { list, .. } = e {
                    seen.extend(list.into_iter().map(|m| (k, m)));
                }
            }
        }
    }
    // The non-owner's and the stale samples may reach the host after the
    // owner's one got through: keep the host pumping until it has dropped
    // both, rather than trusting a fixed sleep (HM-371).
    let end = Instant::now() + Duration::from_secs(20);
    while sim.host.stale_motion() < 2 {
        assert!(
            Instant::now() < end,
            "timed out waiting for: the host to drop both stale samples"
        );
        let ev = sim.host.pump(Duration::from_millis(1));
        sim.host_events.extend(ev);
        for (k, c) in sim.clients.iter_mut().enumerate() {
            for e in c.pump(Duration::ZERO) {
                if let ClientEvent::Motion { list, .. } = e {
                    seen.extend(list.into_iter().map(|m| (k, m)));
                }
            }
        }
    }
    // Then a short quiet spell, so a wrongly relayed sample would show.
    std::thread::sleep(Duration::from_millis(100));
    for (k, c) in sim.clients.iter_mut().enumerate() {
        for e in c.pump(Duration::ZERO) {
            if let ClientEvent::Motion { list, .. } = e {
                seen.extend(list.into_iter().map(|m| (k, m)));
            }
        }
    }
    let ats: Vec<(usize, i32)> = seen.iter().map(|(k, m)| (*k, m.at.pos[0])).collect();
    assert_eq!(
        ats,
        vec![(other, 7)],
        "only the owner's sample, only to the other client"
    );
    assert_eq!(sim.host.stale_motion(), 2);
    let relayed: Vec<&HostEvent> = sim
        .host_events
        .iter()
        .filter(|e| matches!(e, HostEvent::OwnerMotion { .. }))
        .collect();
    assert!(matches!(relayed[..], [HostEvent::OwnerMotion { slot, .. }] if *slot == a));
    assert_ne!(a, b);
}

/// HM-34: the host's level change reaches every client at once, before the
/// new map generation, with the place and landmark to follow from; clients
/// then take the new map's generation and its checkpoint, and nothing of the
/// old map, even on a bad network.
#[test]
fn a_level_change_comes_first_then_the_new_map_and_its_checkpoint() {
    let mut sim = Sim::new(Conditions::bad(34));
    sim.host.set_list(list(6, "a"));
    sim.host
        .set_checkpoint("a2_quarantine_entrance autosave 1", QTransform::default());
    sim.join();
    sim.join();
    sim.until("both converged", |s| s.converged());
    let old_gen = sim.host.world().gen();

    let at = QTransform {
        pos: [-3420 * 32, 3150 * 32, 20 * 32],
        ang: [0, 9000, 0],
    };
    sim.host
        .level_change("a2_pistol", "@tunnels_intro_landmark", at);
    assert_eq!(sim.host.map(), "a2_pistol");
    let mut got: Vec<Vec<ClientEvent>> = vec![Vec::new(), Vec::new()];
    let end = Instant::now() + Duration::from_secs(20);
    while got.iter().any(|g| {
        !g.iter()
            .any(|e| matches!(e, ClientEvent::LevelChange { .. }))
    }) {
        assert!(Instant::now() < end, "the level change never arrived");
        sim.host_events
            .extend(sim.host.pump(Duration::from_millis(1)));
        for (i, c) in sim.clients.iter_mut().enumerate() {
            got[i].extend(c.pump(Duration::ZERO));
        }
    }
    for (i, c) in sim.clients.iter().enumerate() {
        let lc: Vec<&ClientEvent> = got[i]
            .iter()
            .filter(|e| matches!(e, ClientEvent::LevelChange { .. }))
            .collect();
        assert_eq!(
            lc,
            vec![&ClientEvent::LevelChange {
                map: "a2_pistol".into(),
                landmark: "@tunnels_intro_landmark".into(),
                at,
                from: "a2_quarantine_entrance".into(),
                gen: old_gen,
            }],
            "client {i}"
        );
        // The map to be in is the new one at once; the world is still the
        // old generation's until the host's game has loaded.
        assert_eq!(c.map(), Some("a2_pistol"));
        assert_eq!(c.world().gen(), old_gen);
    }

    // The host's game loaded the new map: new generation, list, and the
    // save after arriving.
    sim.host.new_map("a2_pistol");
    sim.host.set_list(list(4, "b"));
    let arrived = QTransform {
        pos: [835 * 32, 413 * 32, 336 * 32],
        ang: [0, 0, 0],
    };
    sim.host.set_checkpoint("a2_pistol autosave 2", arrived);
    sim.until("the clients are in the new generation", |s| s.converged());
    for c in &sim.clients {
        assert_eq!(c.world().gen(), old_gen + 1);
        assert_eq!(c.world().checkpoint().map(|cp| cp.at), Some(arrived));
        assert_eq!(c.world().list().len(), 4);
    }
}

/// HM-136: a client that reads the level change and the new map in one pump
/// (a busy machine) still learns which map and generation the host's game
/// left, though its world has already moved on to the new map.
#[test]
fn a_level_change_read_with_the_new_map_says_which_map_it_leaves() {
    let mut sim = Sim::new(Conditions::none());
    sim.host.set_list(list(3, "a"));
    sim.join();
    sim.until("converged", |s| s.converged());
    let old_gen = sim.host.world().gen();
    sim.host.level_change(
        "a2_pistol",
        "@tunnels_intro_landmark",
        QTransform::default(),
    );
    sim.host.new_map("a2_pistol");
    // Only the host is pumped until both messages are surely there.
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end {
        sim.host_events
            .extend(sim.host.pump(Duration::from_millis(5)));
    }
    let events = sim.clients[0].pump(Duration::ZERO);
    assert_eq!(
        sim.clients[0].world().map(),
        "a2_pistol",
        "both came in one pump"
    );
    let lc: Vec<&ClientEvent> = events
        .iter()
        .filter(|e| matches!(e, ClientEvent::LevelChange { .. }))
        .collect();
    assert_eq!(
        lc,
        vec![&ClientEvent::LevelChange {
            map: "a2_pistol".into(),
            landmark: "@tunnels_intro_landmark".into(),
            at: QTransform::default(),
            from: "a2_quarantine_entrance".into(),
            gen: old_gen,
        }]
    );
}

/// HM-46: after a level change each client says when its game has loaded
/// the new generation (`Loaded`, dropped for another one), and the host
/// says who it still waits for and when everyone may go (`LevelWait`).
#[test]
fn clients_say_they_have_loaded_and_the_host_says_who_it_waits_for() {
    let mut sim = Sim::new(Conditions::bad(46));
    sim.host.set_list(list(6, "a"));
    sim.join();
    sim.join();
    sim.until("both converged", |s| s.converged());
    let old_gen = sim.host.world().gen();
    // A Loaded for the old generation, crossing the new map, is dropped.
    sim.clients[1].send_loaded();
    sim.host.new_map("a2_pistol");
    sim.host.set_list(list(4, "b"));
    sim.until("the clients are in the new generation", |s| s.converged());
    let gen = sim.host.world().gen();
    assert_eq!(gen, old_gen + 1);
    sim.host.level_wait(&[1, 2]);
    sim.clients[0].send_loaded();
    let mut loaded = Vec::new();
    let mut waits: Vec<Vec<ClientEvent>> = vec![Vec::new(), Vec::new()];
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        for e in sim.host.pump(Duration::from_millis(1)) {
            if let HostEvent::Loaded { slot } = e {
                loaded.push(slot);
            }
        }
        for (i, c) in sim.clients.iter_mut().enumerate() {
            waits[i].extend(
                c.pump(Duration::ZERO)
                    .into_iter()
                    .filter(|e| matches!(e, ClientEvent::LevelWait { .. })),
            );
        }
        if !loaded.is_empty() && waits.iter().all(|w| !w.is_empty()) {
            break;
        }
        assert!(Instant::now() < end, "Loaded or LevelWait never arrived");
    }
    let slot0 = sim.clients[0].slot().unwrap();
    assert_eq!(
        loaded,
        vec![slot0],
        "only the new generation's Loaded counts"
    );
    for w in &waits {
        assert_eq!(
            w,
            &vec![ClientEvent::LevelWait {
                gen,
                waiting: vec![1, 2]
            }]
        );
    }
    // Everyone may go.
    sim.host.level_wait(&[]);
    let mut go = [false, false];
    while !go.iter().all(|g| *g) {
        assert!(Instant::now() < end, "the go never arrived");
        sim.host.pump(Duration::from_millis(1));
        for (i, c) in sim.clients.iter_mut().enumerate() {
            if c.pump(Duration::ZERO).iter().any(|e| {
                matches!(e, ClientEvent::LevelWait { gen: g, waiting } if *g == gen && waiting.is_empty())
            }) {
                go[i] = true;
            }
        }
    }
}

// ---- HM-35: the snapshot a late joiner gets ----

fn q(x: i32) -> QTransform {
    QTransform {
        pos: [x, 2 * x, 3],
        ang: [0, (100 * x) as i16, 0],
    }
}

/// A host's world after some play: a door open, one-shot logic fired, a
/// puzzle solved, a prop broken, an enemy killed, a prop at a new rest, an
/// enemy it made later, enemies moving, a checkpoint.
fn played_world() -> World {
    let mut w = World::new();
    w.new_gen("a2_pistol");
    w.set_list(list(20, "a"));
    let with = |f: u16| EntState {
        flags: f,
        ..EntState::default()
    };
    w.set(3, with(flags::OPEN)).unwrap();
    w.set(4, with(flags::FIRED)).unwrap();
    w.set(
        5,
        EntState {
            flags: flags::SOLVED,
            count: 1000,
            ..EntState::default()
        },
    )
    .unwrap();
    // A prop that moved, then broke: its motion must not reach a newcomer.
    w.set_motion(
        10,
        Moving {
            id: 6,
            at: q(6),
            ..Moving::default()
        },
    );
    w.set(6, with(flags::BROKEN)).unwrap();
    // An enemy that walked, then died.
    w.set(
        7,
        EntState {
            health: Some(50),
            ..EntState::default()
        },
    )
    .unwrap();
    w.set_motion(
        11,
        Moving {
            id: 7,
            at: q(7),
            anim: 2,
            ..Moving::default()
        },
    );
    w.set(
        7,
        EntState {
            flags: flags::REMOVED,
            health: Some(0),
            ..EntState::default()
        },
    )
    .unwrap();
    // A prop knocked to a new rest.
    w.set(
        8,
        EntState {
            rest: Some(q(8)),
            epoch: 2,
            ..EntState::default()
        },
    )
    .unwrap();
    // An enemy made later, alive and walking.
    let (z, _) = w.spawn(
        EntState {
            health: Some(100),
            ..EntState::default()
        },
        Spawn {
            class: "npc_zombie".into(),
            name: "check_zombie".into(),
            at: q(9),
            ..Spawn::default()
        },
    );
    w.set_motion(
        12,
        Moving {
            id: z,
            at: q(10),
            anim: 1,
            ..Moving::default()
        },
    );
    w.set_checkpoint("save_top_of_train", q(11));
    w
}

#[test]
fn a_snapshot_brings_a_new_world_to_the_host_s() {
    let host = played_world();
    let snap = host.snapshot(None);
    assert_eq!(snap.gen, host.gen());
    assert_eq!(snap.list.as_deref(), Some(host.list()));
    assert_eq!(snap.states.len(), host.entries().len());
    // The broken prop's and the dead enemy's last samples are left out;
    // the living zombie's is there.
    let moving: Vec<u32> = snap.motion.iter().map(|(_, m)| m.id).collect();
    assert_eq!(moving, vec![21]);

    let mut late = World::new();
    late.enter(snap.gen, &snap.map);
    assert_eq!(late.apply_snapshot(&snap), (host.entries().len(), 0));
    assert_eq!(late.list(), host.list());
    assert!(late.is_listed());
    assert_eq!(late.entries(), host.entries());
    assert_eq!(late.checkpoint(), host.checkpoint());
    assert_eq!(late.motion().len(), 1);
    assert_eq!(late.state_of(21).spawn.unwrap().name, "check_zombie");

    // Taken again (a repeat, or the session's copy and a snapshot), it
    // changes nothing.
    let before = late.clone();
    assert_eq!(late.apply_snapshot(&snap), (0, host.entries().len()));
    assert_eq!(late, before);

    // Another generation's snapshot is dropped whole.
    let mut other = World::new();
    other.enter(snap.gen + 1, "a2_hideout");
    assert_eq!(other.apply_snapshot(&snap), (0, 0));
    assert!(other.entries().is_empty());
}

#[test]
fn a_snapshot_crossing_live_messages_never_goes_back() {
    let mut host = played_world();
    let old = host.snapshot(None);
    // The door closes and the zombie is hurt after the snapshot was made;
    // the client gets those live first, the snapshot after.
    host.set(3, EntState::default()).unwrap();
    host.set(
        21,
        EntState {
            health: Some(40),
            spawn: host.state_of(21).spawn,
            ..EntState::default()
        },
    )
    .unwrap();
    let mut client = World::new();
    client.enter(host.gen(), host.map());
    for id in [3, 21] {
        let e = host.get(id).unwrap();
        client.apply(host.gen(), id, e.ver, e.state.clone());
    }
    let (_, stale) = client.apply_snapshot(&old);
    assert_eq!(stale, 2, "the door and the zombie are newer already");
    assert_eq!(client.state_of(3), EntState::default());
    assert_eq!(client.state_of(21).health, Some(40));
    // A newer snapshot then matches the host exactly.
    client.apply_snapshot(&host.snapshot(None));
    assert_eq!(client.entries(), host.entries());
}

#[test]
fn a_partial_snapshot_has_only_those_entities() {
    let host = played_world();
    let only: std::collections::BTreeSet<u32> = [3, 21, 99].into_iter().collect();
    let part = host.snapshot(Some(&only));
    let ids: Vec<u32> = part.states.iter().map(|(id, _, _)| *id).collect();
    assert_eq!(ids, vec![3, 21]);
    assert!(part.list.is_none());
    assert!(part.checkpoint.is_none());
    assert_eq!(part.motion.len(), 1);
}

/// A player who joins after the host has played gets exactly the host's
/// world over a bad network, and a snapshot sent again (a repair) to that
/// player alone changes nothing in it.
#[test]
fn a_late_joiner_gets_the_host_s_world() {
    let mut sim = Sim::new(Conditions::bad(35));
    let played = played_world();
    sim.host.set_list(played.list().to_vec());
    for (id, e) in played.entries() {
        match &e.state.spawn {
            Some(sp) => {
                let mut st = e.state.clone();
                st.spawn = None;
                sim.host.spawn(st, sp.clone());
            }
            None => {
                sim.host.set_state(*id, e.state.clone());
            }
        }
    }
    sim.host
        .set_checkpoint("save_top_of_train", QTransform::default());
    sim.join();
    sim.until("the late joiner has the host's world", |s| s.converged());
    let slot = sim.clients[0].slot().unwrap();
    let before = sim.clients[0].world().clone();
    assert!(sim.host.snapshot_to(slot, None));
    assert!(!sim.host.snapshot_to(9, None), "no client has slot 9");
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        sim.pump();
    }
    assert_eq!(sim.clients[0].world(), &before);
}

/// HM-40: the host's digest reaches every client (after the states it
/// covers, so a converged client's own digest equals it); a client's reply
/// naming an entity its game shows otherwise comes back as a desync event,
/// and the host's repair sends that client the entity's state as a restate
/// and its bucket's states again, under a bad network.
#[test]
fn a_digest_finds_a_desync_and_the_repair_comes_back() {
    use hlamp_net::digest;
    let mut sim = Sim::new(Conditions::bad(40));
    sim.host.set_list(list(40, "a"));
    sim.join();
    sim.join();
    let open = EntState {
        flags: flags::OPEN,
        ..EntState::default()
    };
    sim.host.set_state(3, open.clone());
    sim.host.set_state(35, open.clone());
    sim.until("converged", |s| s.converged());
    sim.host.send_digest();
    let mut digests: Vec<Option<Vec<u64>>> = vec![None, None];
    let end = Instant::now() + Duration::from_secs(10);
    while digests.iter().any(|d| d.is_none()) {
        assert!(Instant::now() < end, "the digest never came");
        sim.host.pump(Duration::from_millis(1));
        for (i, c) in sim.clients.iter_mut().enumerate() {
            for e in c.pump(Duration::ZERO) {
                if let ClientEvent::Digest(b) = e {
                    digests[i] = Some(b);
                }
            }
        }
    }
    for (i, d) in digests.iter().enumerate() {
        let mine = digest::digest(sim.clients[i].world());
        assert!(
            digest::differing(d.as_ref().unwrap(), &mine).is_empty(),
            "client {i}"
        );
    }
    // Client 1's game shows door 3 shut although the host has it open.
    let differs = [3u32].into_iter().collect();
    let theirs = digest::digest_with(sim.clients[1].world(), &differs);
    let buckets = digest::differing(digests[1].as_ref().unwrap(), &theirs);
    assert_eq!(buckets, vec![digest::bucket_of(3) as u8]);
    sim.clients[1].send_digest_reply(buckets.clone(), vec![3]);
    let slot = sim.clients[1].slot().unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    let (got_buckets, got_ids) = loop {
        assert!(Instant::now() < end, "the reply never came");
        let mut found = None;
        for e in sim.host.pump(Duration::from_millis(1)) {
            if let HostEvent::Desync {
                slot: s,
                buckets,
                ids,
            } = e
            {
                assert_eq!(s, slot);
                found = Some((buckets, ids));
            }
        }
        for c in &mut sim.clients {
            c.pump(Duration::ZERO);
        }
        if let Some(f) = found {
            break f;
        }
    };
    assert_eq!((got_buckets.clone(), got_ids.clone()), (buckets, vec![3]));
    // Bucket 3 holds 3 and 35: both sent again (versioned), 3 also restated.
    assert_eq!(sim.host.repair_to(slot, &got_buckets, &got_ids), Some(3));
    assert_eq!(sim.host.repair_to(9, &got_buckets, &got_ids), None);
    let end = Instant::now() + Duration::from_secs(10);
    let mut restated = Vec::new();
    while restated.is_empty() {
        assert!(Instant::now() < end, "the repair never came");
        sim.host.pump(Duration::from_millis(1));
        for (i, c) in sim.clients.iter_mut().enumerate() {
            for e in c.pump(Duration::ZERO) {
                if let ClientEvent::Restate { id, state } = e {
                    assert_eq!(i, 1, "only the asking client is repaired");
                    restated.push((id, state));
                }
            }
        }
    }
    assert_eq!(restated, vec![(3, open)]);
    assert!(sim.converged(), "{}", sim.describe());
}

/// HM-43: every player gets all the resin found. The host counts each item
/// once, whoever asks and however often; the total reaches every client
/// under a bad network, is carried across a level change, and a client
/// that joins after three finds gets all three in its snapshot.
#[test]
fn resin_found_is_counted_once_and_reaches_everyone() {
    let mut sim = Sim::new(Conditions::bad(43));
    let resin = |id: u32, class: &str| Listed {
        id,
        class: class.into(),
        name: String::new(),
        pos: [id as i32 * 320, 64, 0],
    };
    sim.host.set_list(vec![
        resin(1, "item_hlvr_crafting_currency_small"),
        resin(2, "item_hlvr_crafting_currency_small"),
        resin(3, "item_hlvr_crafting_currency_large"),
    ]);
    sim.join();
    sim.join();
    sim.until("both clients are in", |s| s.converged());
    let campaign = sim.host.world().resin().unwrap().campaign;

    // Two players ask for the same item at once, one of them twice: it
    // counts once.
    for c in 0..2 {
        sim.clients[c].request(1, Action::Resin(1));
    }
    sim.clients[0].request(1, Action::Resin(1));
    sim.until("three requests reach the host", |s| {
        s.host_events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    HostEvent::Request {
                        action: Action::Resin(_),
                        ..
                    }
                )
            })
            .count()
            == 3
    });
    let mut counted = 0;
    let mut refused = 0;
    let events: Vec<HostEvent> = sim.host_events.drain(..).collect();
    for e in events {
        if let HostEvent::Request {
            id,
            action: Action::Resin(n),
            ..
        } = e
        {
            match sim.host.count_resin(id, n as u32) {
                Ok(_) => counted += 1,
                Err(why) => {
                    assert!(why.contains("already counted"), "{why}");
                    refused += 1;
                }
            }
        }
    }
    assert_eq!((counted, refused), (1, 2));
    // The host's own player stores the large one: once, however often.
    assert_eq!(sim.host.count_resin(3, 5).unwrap().total, 6);
    assert!(sim.host.count_resin(3, 5).is_err());
    assert!(sim.host.count_resin(99, 1).is_err(), "no such item");
    sim.until("both clients have the total", |s| {
        s.clients
            .iter()
            .all(|c| c.world().resin().map(|r| r.total) == Some(6))
    });

    // A level change: a new map generation keeps the campaign's resin, and
    // the new map's first item counts.
    sim.host.new_map("a2_pistol");
    sim.host
        .set_list(vec![resin(1, "item_hlvr_crafting_currency_small")]);
    let r = sim.host.count_resin(1, 1).unwrap();
    assert_eq!((r.campaign, r.total), (campaign, 7));
    sim.until("both clients have the new total", |s| {
        s.clients
            .iter()
            .all(|c| c.world().resin().map(|r| r.total) == Some(7))
    });

    // A player joining now gets everything found so far.
    sim.join();
    sim.until("the late joiner has the total", |s| {
        s.clients[2].world().resin() == s.host.world().resin()
    });
}

/// HM-43: the same map loaded again (a reload) gives its items other ids
/// but not other places, so an item counted before can't count again.
#[test]
fn a_reloaded_map_s_resin_does_not_count_twice() {
    let mut w = World::new();
    w.new_gen("a2_pistol");
    w.start_resin(5);
    let item = |id| Listed {
        id,
        class: "item_hlvr_crafting_currency_small".into(),
        name: String::new(),
        pos: [100, 200, 300],
    };
    w.set_list(vec![item(4)]);
    assert_eq!(w.count_resin(4, 1).unwrap().total, 1);
    w.new_gen("a2_pistol");
    w.set_list(vec![item(9)]);
    assert!(w.count_resin(9, 1).is_err());
    assert_eq!(w.resin().unwrap().total, 1);
}
