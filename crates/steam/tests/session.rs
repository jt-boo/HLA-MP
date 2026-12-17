//! The HLA-MP session (host and clients from `hlamp-net`) over the messages
//! transport, on the in-memory wire: the same code path as Steam, minus
//! Steam.

use std::time::{Duration, Instant};

use hlamp_net::{Client, ClientEvent, Host, HostEvent, Pose, Transform};
use hlamp_steam::messages::memory::{MemoryNet, MemoryWire};
use hlamp_steam::MessagesTransport;

const HOST_ID: u64 = 1000;
const ADDON: &str = "0.1.0";

fn pose(x: f32) -> Pose {
    let t = Transform {
        pos: [x, 0.0, 64.0],
        ang: [0.0, 0.0, 0.0],
    };
    Pose {
        seq: 0,
        head: t,
        left: Some(t),
        right: None,
        ..Default::default()
    }
}

type H = Host<MessagesTransport<MemoryWire>>;
type C = Client<MessagesTransport<MemoryWire>>;

fn pump_until(
    host: &mut H,
    clients: &mut [C],
    host_seen: &mut Vec<HostEvent>,
    seen: &mut [Vec<ClientEvent>],
    done: impl Fn(&[HostEvent], &[Vec<ClientEvent>]) -> bool,
) {
    let start = Instant::now();
    while !done(host_seen, seen) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "timed out: {host_seen:?} {seen:?}"
        );
        host_seen.extend(host.pump(Duration::from_millis(1)));
        for (c, s) in clients.iter_mut().zip(seen.iter_mut()) {
            s.extend(c.pump(Duration::from_millis(1)));
        }
    }
}

#[test]
fn players_join_see_poses_and_leave() {
    let net = MemoryNet::new();
    let members = [HOST_ID, 1, 2, 3];
    let t = MessagesTransport::host(net.wire(HOST_ID), move |id| members.contains(&id));
    let mut host = Host::new(t, "host", ADDON, "a1_intro_world");
    let mut clients: Vec<C> = (1..=3u64)
        .map(|id| {
            let t = MessagesTransport::client(net.wire(id), HOST_ID, Duration::from_secs(5));
            Client::new(t, &format!("p{id}"), ADDON)
        })
        .collect();
    let mut hs = Vec::new();
    let mut cs = vec![Vec::new(); 3];
    pump_until(&mut host, &mut clients, &mut hs, &mut cs, |h, _| {
        h.iter()
            .filter(|e| matches!(e, HostEvent::Joined { .. }))
            .count()
            == 3
    });
    for c in &clients {
        assert!(c.slot().is_some());
        assert_eq!(c.map(), Some("a1_intro_world"));
    }

    // A pose from player 1 reaches the others through the host.
    clients[0].send_pose(pose(42.0));
    let slot0 = clients[0].slot().unwrap();
    pump_until(&mut host, &mut clients, &mut hs, &mut cs, |_, cs| {
        [1, 2].iter().all(|&i| {
            cs[i].iter().any(|e| {
                matches!(e, ClientEvent::Pose { slot, pose } if *slot == slot0 && pose.head.pos[0] == 42.0)
            })
        })
    });

    // Player 2 leaves; everyone hears.
    let slot1 = clients[1].slot().unwrap();
    clients[1].leave();
    pump_until(&mut host, &mut clients, &mut hs, &mut cs, |h, cs| {
        h.contains(&HostEvent::Left { slot: slot1 })
            && cs[0].contains(&ClientEvent::Left { slot: slot1 })
            && cs[2].contains(&ClientEvent::Left { slot: slot1 })
    });

    // The host goes away: the rest are disconnected.
    drop(host);
    let start = Instant::now();
    for i in [0, 2] {
        while !cs[i].contains(&ClientEvent::Disconnected) {
            assert!(start.elapsed() < Duration::from_secs(5));
            cs[i].extend(clients[i].pump(Duration::from_millis(1)));
        }
    }
}

#[test]
fn a_stranger_gets_no_slot() {
    let net = MemoryNet::new();
    let t = MessagesTransport::host(net.wire(HOST_ID), |id| id == HOST_ID);
    let mut host = Host::new(t, "host", ADDON, "m");
    let t = MessagesTransport::client(net.wire(7), HOST_ID, Duration::from_millis(300));
    let mut clients = vec![Client::new(t, "stranger", ADDON)];
    let mut hs = Vec::new();
    let mut cs = vec![Vec::new()];
    pump_until(&mut host, &mut clients, &mut hs, &mut cs, |_, cs| {
        cs[0].contains(&ClientEvent::Disconnected)
    });
    assert!(hs.is_empty());
    assert_eq!(clients[0].slot(), None);
}
