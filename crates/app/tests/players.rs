//! The launcher's player list: who is in the session and their pings, as
//! each side's app sees it. No game is needed: the apps only wait for their
//! consoles, which never answer here.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use hlamp_app::{App, Config, PlayerRow};
use hlamp_net::local::{LocalClient, LocalHost};

fn quiet_config(name: &str) -> Config {
    // Port 9 (discard) on loopback: nothing listens, the console stays offline.
    Config::new(SocketAddr::from(([127, 0, 0, 1], 9)), name)
}

fn row(slot: u8, name: &str, me: bool) -> (u8, String, bool) {
    (slot, name.to_string(), me)
}

fn who(rows: &[PlayerRow]) -> Vec<(u8, String, bool)> {
    rows.iter()
        .map(|r| (r.slot, r.name.clone(), r.me))
        .collect()
}

#[test]
fn both_sides_list_everyone_with_their_ping() {
    let t = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = t.local_addr();
    let mut host = App::host(t, quiet_config("host"), Box::new(|_| {}));
    let mut client = App::join(
        LocalClient::connect(addr).unwrap(),
        quiet_config("guest"),
        Box::new(|_| {}),
    );
    assert!(host.in_session());

    let end = Instant::now() + Duration::from_secs(10);
    loop {
        host.step(Duration::from_millis(2));
        client.step(Duration::from_millis(2));
        let (h, c) = (host.players(), client.players());
        let pinged =
            |rows: &[PlayerRow]| rows.len() == 2 && rows.iter().all(|r| r.ping_ms.is_some());
        if pinged(&h) && pinged(&c) {
            assert_eq!(who(&h), [row(0, "host", true), row(1, "guest", false)]);
            assert_eq!(who(&c), [row(0, "host", false), row(1, "guest", true)]);
            assert_eq!(h[0].ping_ms, Some(0));
            assert!(h[1].ping_ms.unwrap() < 1000);
            assert!(client.in_session() && client.ended().is_none());
            break;
        }
        assert!(Instant::now() < end, "host {h:?}, client {c:?}");
    }

    client.shutdown();
    let end = Instant::now() + Duration::from_secs(5);
    while host.players().len() != 1 {
        host.step(Duration::from_millis(2));
        assert!(Instant::now() < end, "the guest is still listed");
    }
}
